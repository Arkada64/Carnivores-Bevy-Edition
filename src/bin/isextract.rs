//! InstallShield v5/v6 cabinet extractor.
//!
//! Use for installers that ship `data1.hdr` + `data1.cab` (Carnivores 2's ISO,
//! for example). The `.hdr` holds the directory of files and the `.cab` holds
//! the data, chunked and raw-deflate compressed. Version 6+ may additionally
//! scramble the byte stream, which is undone by a continuous seed.
//!
//! ```text
//! cargo run --bin isextract -- data1.hdr data1.cab --list
//! cargo run --bin isextract -- data1.hdr data1.cab -o extracted/carnivores2
//! ```

use std::env;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use flate2::read::DeflateDecoder;
use md5::{Digest, Md5};

type Result<T> = std::result::Result<T, String>;

const CAB_SIGNATURE: u32 = 0x2863_5349; // "ISc("

const FILE_SPLIT: u16 = 1;
const FILE_OBFUSCATED: u16 = 2;
const FILE_COMPRESSED: u16 = 4;
const FILE_INVALID: u16 = 8;

/// Documented v5 descriptor size; only the tests need the constant.
#[allow(dead_code)]
const DESCRIPTOR_SIZE_V5: usize = 0x3A;
const DESCRIPTOR_SIZE_V6: usize = 0x57;

fn main() {
    if let Err(message) = run() {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut output = PathBuf::from("extracted");
    let mut list_only = false;
    let mut verbose = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-o" | "--output" => {
                output = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "-o/--output needs a directory".to_string())?,
                );
            }
            "--list" => list_only = true,
            "--verbose" | "-v" => verbose = true,
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option '{other}'"));
            }
            other => positional.push(PathBuf::from(other)),
        }
    }

    if positional.len() != 2 {
        print_help();
        return Err("expected exactly two paths: <data.hdr> <data.cab>".to_string());
    }

    let hdr_path = &positional[0];
    let cab_path = &positional[1];

    let cabinet = Cabinet::open(hdr_path)?;
    cabinet.report();

    if list_only {
        cabinet.list();
        return Ok(());
    }

    cabinet.extract(cab_path, &output, verbose)
}

fn print_help() {
    println!(
        "\
isextract - InstallShield v5/v6 cabinet extractor

USAGE:
    isextract <data.hdr> <data.cab> [OPTIONS]

OPTIONS:
    -o, --output <DIR>   Where to write files (default: ./extracted)
        --list           Print the file table without extracting
    -v, --verbose        Print every extracted path
    -h, --help           Show this help
"
    );
}

// ---------------------------------------------------------------- header ---

struct CommonHeader {
    signature: u32,
    version: u32,
    #[allow(dead_code)]
    volume_info: u32,
    cab_descriptor_offset: u32,
    cab_descriptor_size: u32,
}

impl CommonHeader {
    fn parse(data: &[u8]) -> Result<Self> {
        Ok(Self {
            signature: read_u32(data, 0)?,
            version: read_u32(data, 4)?,
            volume_info: read_u32(data, 8)?,
            cab_descriptor_offset: read_u32(data, 12)?,
            cab_descriptor_size: read_u32(data, 16)?,
        })
    }

    fn major_version(&self) -> u32 {
        (self.version >> 12) & 0xF
    }
}

struct CabDescriptor {
    file_table_offset: u32,
    file_table_offset2: u32,
    directory_count: u32,
    file_count: u32,
}

impl CabDescriptor {
    fn parse(data: &[u8], base: usize) -> Result<Self> {
        Ok(Self {
            file_table_offset: read_u32(data, base + 0x0C)?,
            // Offset 0x14/0x18 hold the file table size; not needed to read it.
            directory_count: read_u32(data, base + 0x1C)?,
            file_count: read_u32(data, base + 0x28)?,
            file_table_offset2: read_u32(data, base + 0x2C)?,
        })
    }
}

// ----------------------------------------------------------- descriptors ---

#[derive(Debug)]
struct Descriptor {
    name_offset: u32,
    directory_index: u16,
    flags: u16,
    expanded_size: u64,
    compressed_size: u64,
    data_offset: u64,
    md5: [u8; 16],
    volume: Option<u16>,
}

impl Descriptor {
    /// v5 and older: 0x3A bytes reached through the offset table.
    /// v6 and newer: 0x57-byte flat records with 64-bit sizes.
    fn parse(data: &[u8], offset: usize, major_version: u32) -> Result<Self> {
        if major_version <= 5 {
            let md5 = data
                .get(offset + 0x2A..offset + 0x2A + 16)
                .ok_or_else(|| format!("descriptor md5 out of bounds at 0x{offset:x}"))?;
            let mut digest = [0u8; 16];
            digest.copy_from_slice(md5);
            Ok(Self {
                name_offset: read_u32(data, offset)?,
                directory_index: read_u16(data, offset + 0x04)?,
                flags: read_u16(data, offset + 0x08)?,
                expanded_size: read_u32(data, offset + 0x0A)? as u64,
                compressed_size: read_u32(data, offset + 0x0E)? as u64,
                data_offset: read_u32(data, offset + 0x26)? as u64,
                md5: digest,
                volume: None,
            })
        } else {
            let md5 = data
                .get(offset + 0x1A..offset + 0x1A + 16)
                .ok_or_else(|| format!("descriptor md5 out of bounds at 0x{offset:x}"))?;
            let mut digest = [0u8; 16];
            digest.copy_from_slice(md5);
            Ok(Self {
                flags: read_u16(data, offset)?,
                expanded_size: read_u64(data, offset + 0x02)?,
                compressed_size: read_u64(data, offset + 0x0A)?,
                data_offset: read_u64(data, offset + 0x12)?,
                md5: digest,
                name_offset: read_u32(data, offset + 0x3A)?,
                directory_index: read_u16(data, offset + 0x3E)?,
                volume: Some(read_u16(data, offset + 0x55)?),
            })
        }
    }

    fn is_compressed(&self) -> bool {
        self.flags & FILE_COMPRESSED != 0
    }

    fn is_invalid(&self) -> bool {
        self.flags & FILE_INVALID != 0
    }

    fn is_split(&self) -> bool {
        self.flags & FILE_SPLIT != 0
    }

    fn is_obfuscated(&self) -> bool {
        self.flags & FILE_OBFUSCATED != 0
    }
}

struct FileRecord {
    index: usize,
    name: String,
    directory: String,
    descriptor: Descriptor,
}

impl FileRecord {
    fn relative_path(&self) -> PathBuf {
        let mut path = PathBuf::new();
        for part in self
            .directory
            .split(['/', '\\'])
            .filter(|part| !part.is_empty() && *part != ".")
        {
            if part == ".." {
                continue;
            }
            path.push(part);
        }
        path.push(&self.name);
        path
    }
}

struct Cabinet {
    common: CommonHeader,
    descriptor: CabDescriptor,
    directories: Vec<String>,
    files: Vec<FileRecord>,
}

impl Cabinet {
    fn open(hdr_path: &PathBuf) -> Result<Self> {
        let data = fs::read(hdr_path)
            .map_err(|error| format!("cannot read {}: {error}", hdr_path.display()))?;
        if data.len() < 20 {
            return Err("header file is shorter than the common header".to_string());
        }

        let common = CommonHeader::parse(&data)?;
        if common.signature != CAB_SIGNATURE {
            return Err(format!(
                "not an InstallShield header: signature 0x{:08x}",
                common.signature
            ));
        }

        let base = common.cab_descriptor_offset as usize;
        if base >= data.len() {
            return Err("cabinet descriptor offset is outside the header file".to_string());
        }
        let descriptor = CabDescriptor::parse(&data, base)?;

        let file_table_base = base + descriptor.file_table_offset as usize;
        let entries = descriptor.directory_count as usize
            + if common.major_version() <= 5 {
                descriptor.file_count as usize
            } else {
                0
            };

        let mut offsets = Vec::with_capacity(entries);
        for index in 0..entries {
            offsets.push(read_u32(&data, file_table_base + index * 4)?);
        }

        let mut directories = Vec::with_capacity(descriptor.directory_count as usize);
        for offset in offsets.iter().take(descriptor.directory_count as usize) {
            directories.push(read_string(&data, file_table_base + *offset as usize)?);
        }

        let mut files = Vec::with_capacity(descriptor.file_count as usize);
        for index in 0..descriptor.file_count as usize {
            let offset = if common.major_version() <= 5 {
                let table_index = descriptor.directory_count as usize + index;
                let relative = *offsets
                    .get(table_index)
                    .ok_or_else(|| format!("file table is missing entry {table_index}"))?;
                file_table_base + relative as usize
            } else {
                file_table_base
                    + descriptor.file_table_offset2 as usize
                    + index * DESCRIPTOR_SIZE_V6
            };

            let descriptor = Descriptor::parse(&data, offset, common.major_version())?;
            let name = if descriptor.is_invalid() {
                String::new()
            } else {
                read_string(&data, file_table_base + descriptor.name_offset as usize)?
            };
            let directory = directories
                .get(descriptor.directory_index as usize)
                .cloned()
                .unwrap_or_default();

            files.push(FileRecord {
                index,
                name,
                directory,
                descriptor,
            });
        }

        Ok(Self {
            common,
            descriptor,
            directories,
            files,
        })
    }

    fn report(&self) {
        println!(
            "InstallShield cabinet: version 0x{:08x} (major {}), {} files in {} directories",
            self.common.version,
            self.common.major_version(),
            self.descriptor.file_count,
            self.descriptor.directory_count
        );
        println!(
            "Cab descriptor at 0x{:x} ({} bytes)",
            self.common.cab_descriptor_offset, self.common.cab_descriptor_size
        );
        if !self.directories.is_empty() {
            println!("Directories: {}", self.directories.join(", "));
        }
    }

    fn list(&self) {
        println!(
            "\n{:>4}  {:>5}  {:>12}  {:>12}  {:>10}  Path",
            "Idx", "Flags", "Expanded", "Compressed", "Offset"
        );
        for file in &self.files {
            let mut flags = String::new();
            if file.descriptor.is_compressed() {
                flags.push('C');
            }
            if file.descriptor.is_split() {
                flags.push('S');
            }
            if file.descriptor.flags & FILE_OBFUSCATED != 0 {
                flags.push('O');
            }
            if file.descriptor.is_invalid() {
                flags.push('X');
            }
            println!(
                "{:4}  {:>5}  {:12}  {:12}  0x{:08x}  {}",
                file.index,
                if flags.is_empty() { "-" } else { &flags },
                file.descriptor.expanded_size,
                file.descriptor.compressed_size,
                file.descriptor.data_offset,
                file.relative_path().display()
            );
        }

        let invalid = self
            .files
            .iter()
            .filter(|file| file.descriptor.is_invalid())
            .count();
        let compressed = self
            .files
            .iter()
            .filter(|file| file.descriptor.is_compressed() && !file.descriptor.is_invalid())
            .count();
        let loose = self
            .files
            .iter()
            .filter(|file| !file.descriptor.is_compressed() && !file.descriptor.is_invalid())
            .count();
        println!(
            "\nTotal: {} files ({} compressed, {} loose, {} invalid)",
            self.files.len(),
            compressed,
            loose,
            invalid
        );
    }

    fn extract(&self, cab_path: &PathBuf, output: &PathBuf, verbose: bool) -> Result<()> {
        let cab = File::open(cab_path)
            .map_err(|error| format!("cannot read {}: {error}", cab_path.display()))?;
        let mut cab = BufReader::new(cab);

        fs::create_dir_all(output)
            .map_err(|error| format!("cannot create {}: {error}", output.display()))?;

        let mut extracted = 0usize;
        let mut loose = 0usize;
        let mut invalid = 0usize;
        let mut failed = 0usize;
        let mut warned_volume = false;

        for file in &self.files {
            if let Some(volume) = file.descriptor.volume {
                if volume > 1 && !warned_volume {
                    eprintln!(
                        "note: some files belong to volume {volume}; only the supplied cab is read"
                    );
                    warned_volume = true;
                }
            }
            if file.descriptor.is_invalid() {
                invalid += 1;
                continue;
            }
            if !file.descriptor.is_compressed() {
                // Uncompressed files live beside the installer, not in the cab.
                loose += 1;
                if verbose {
                    println!("  loose (not in cab): {}", file.relative_path().display());
                }
                continue;
            }
            if file.descriptor.is_split() {
                eprintln!(
                    "  skipping {}: spans multiple cab volumes",
                    file.relative_path().display()
                );
                failed += 1;
                continue;
            }

            let relative = file.relative_path();
            let destination = output.join(&relative);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
            }

            let mut sink = File::create(&destination)
                .map_err(|error| format!("cannot write {}: {error}", destination.display()))?;

            match extract_stream(&mut cab, file, &mut sink) {
                Ok((written, digest)) => {
                    if written != file.descriptor.expanded_size {
                        eprintln!(
                            "  {}: wrote {written} bytes, expected {}",
                            relative.display(),
                            file.descriptor.expanded_size
                        );
                        failed += 1;
                    } else if file.descriptor.md5 != [0u8; 16]
                        && file.descriptor.md5 != digest
                    {
                        eprintln!(
                            "  {}: md5 mismatch (got {}, expected {})",
                            relative.display(),
                            hex(&digest),
                            hex(&file.descriptor.md5)
                        );
                        failed += 1;
                    } else {
                        extracted += 1;
                    }
                    if verbose {
                        println!("  {} -> {}", file.name, destination.display());
                    } else if extracted % 100 == 0 {
                        println!("  {extracted} files extracted...");
                    }
                }
                Err(message) => {
                    eprintln!("  {}: {message}", relative.display());
                    failed += 1;
                }
            }
        }

        println!(
            "\nDone: {extracted} extracted, {loose} loose files skipped, {invalid} invalid entries, {failed} failed"
        );
        println!("Output: {}", output.display());

        if failed > 0 {
            return Err(format!("{failed} file(s) failed"));
        }
        Ok(())
    }
}

// ------------------------------------------------------------ extraction ---

/// One compressed file: repeated `[u16 chunk_size][raw deflate chunk]`.
fn extract_stream(
    cab: &mut BufReader<File>,
    file: &FileRecord,
    sink: &mut File,
) -> Result<(u64, [u8; 16])> {
    cab.seek(SeekFrom::Start(file.descriptor.data_offset))
        .map_err(|error| format!("seek failed: {error}"))?;

    let mut source = ScrambledReader {
        inner: cab,
        seed: 0,
        obfuscated: file.descriptor.is_obfuscated(),
    };
    let mut hasher = Md5::new();
    let mut written = 0u64;

    while written < file.descriptor.expanded_size {
        let mut size_bytes = [0u8; 2];
        source
            .read_exact(&mut size_bytes)
            .map_err(|_| "unexpected end of cab reading a chunk size".to_string())?;
        let chunk_size = u16::from_le_bytes(size_bytes) as usize;
        if chunk_size == 0 {
            break;
        }

        let mut chunk = vec![0u8; chunk_size];
        source
            .read_exact(&mut chunk)
            .map_err(|_| format!("unexpected end of cab reading a {chunk_size}-byte chunk"))?;

        let mut decoder = DeflateDecoder::new(&chunk[..]);
        let mut decompressed = Vec::new();
        decoder
            .read_to_end(&mut decompressed)
            .map_err(|error| format!("deflate error: {error}"))?;

        sink.write_all(&decompressed)
            .map_err(|error| format!("write failed: {error}"))?;
        hasher.update(&decompressed);
        written += decompressed.len() as u64;
    }

    Ok((written, hasher.finalize().into()))
}

/// Undoes the v6+ byte scramble, carrying the seed across every byte read
/// (chunk size prefixes included).
struct ScrambledReader<'a> {
    inner: &'a mut BufReader<File>,
    seed: u32,
    obfuscated: bool,
}

impl Read for ScrambledReader<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        if self.obfuscated {
            unscramble(&mut buffer[..read], &mut self.seed);
        }
        Ok(read)
    }
}

fn unscramble(bytes: &mut [u8], seed: &mut u32) {
    for byte in bytes {
        let value = *byte ^ 0xD5;
        let value = value.rotate_right(2);
        *byte = value.wrapping_sub((*seed % 0x47) as u8);
        *seed = seed.wrapping_add(1);
    }
}

// ---------------------------------------------------------------- helpers ---

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| format!("read out of bounds at 0x{offset:x}"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| format!("read out of bounds at 0x{offset:x}"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64> {
    let bytes = data
        .get(offset..offset + 8)
        .ok_or_else(|| format!("read out of bounds at 0x{offset:x}"))?;
    Ok(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn read_string(data: &[u8], offset: usize) -> Result<String> {
    if offset >= data.len() {
        return Err(format!("string offset 0x{offset:x} is outside the header"));
    }
    let end = data[offset..]
        .iter()
        .position(|byte| *byte == 0)
        .map(|length| offset + length)
        .unwrap_or(data.len());
    Ok(String::from_utf8_lossy(&data[offset..end]).into_owned())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u16(buffer: &mut [u8], offset: usize, value: u16) {
        buffer[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u32(buffer: &mut [u8], offset: usize, value: u32) {
        buffer[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put_u64(buffer: &mut [u8], offset: usize, value: u64) {
        buffer[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn v5_descriptor_layout() {
        let mut record = vec![0u8; DESCRIPTOR_SIZE_V5];
        put_u32(&mut record, 0x00, 0x1111);
        put_u16(&mut record, 0x04, 3);
        put_u16(&mut record, 0x08, FILE_COMPRESSED | FILE_OBFUSCATED);
        put_u32(&mut record, 0x0A, 999);
        put_u32(&mut record, 0x0E, 321);
        put_u32(&mut record, 0x26, 0x4000);

        let descriptor = Descriptor::parse(&record, 0, 5).unwrap();
        assert_eq!(descriptor.name_offset, 0x1111);
        assert_eq!(descriptor.directory_index, 3);
        assert_eq!(descriptor.expanded_size, 999);
        assert_eq!(descriptor.compressed_size, 321);
        assert_eq!(descriptor.data_offset, 0x4000);
        assert!(descriptor.is_compressed());
        assert!(descriptor.is_obfuscated());
    }

    #[test]
    fn v6_descriptor_layout() {
        let mut record = vec![0u8; DESCRIPTOR_SIZE_V6];
        put_u16(&mut record, 0x00, FILE_COMPRESSED);
        put_u64(&mut record, 0x02, 0x1234567);
        put_u64(&mut record, 0x0A, 0x89abc);
        put_u64(&mut record, 0x12, 0x240c3862);
        let digest: Vec<u8> = (0u8..0x10).collect();
        record[0x1A..0x2A].copy_from_slice(&digest);
        put_u32(&mut record, 0x3A, 0x24CC);
        put_u16(&mut record, 0x3E, 4);
        put_u16(&mut record, 0x55, 2);

        let descriptor = Descriptor::parse(&record, 0, 7).unwrap();
        assert_eq!(descriptor.expanded_size, 0x1234567);
        assert_eq!(descriptor.compressed_size, 0x89abc);
        assert_eq!(descriptor.data_offset, 0x240c3862);
        assert_eq!(descriptor.name_offset, 0x24CC);
        assert_eq!(descriptor.directory_index, 4);
        assert_eq!(descriptor.volume, Some(2));
        assert_eq!(descriptor.md5, digest.as_slice());
    }

    #[test]
    fn unscramble_seed_carries_across_reads() {
        let blob: Vec<u8> = (0..768u32).map(|value| value as u8).collect();

        let mut whole = blob.clone();
        let mut seed = 0;
        unscramble(&mut whole, &mut seed);

        let mut first = blob[..100].to_vec();
        let mut seed = 0;
        unscramble(&mut first, &mut seed);

        let mut second = blob[100..].to_vec();
        unscramble(&mut second, &mut seed);

        first.extend_from_slice(&second);
        assert_eq!(first, whole);
    }
}
