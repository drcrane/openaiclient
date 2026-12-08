#![allow(dead_code)]
#![allow(unused_imports)]

//use std::fs;
use std::fs::{self, File, OpenOptions};
//use std::io;
use std::io::{self, Read, Write, Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::env;
use std::process;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::string;
use std::collections::HashMap;
use thiserror::Error;
use ignore::gitignore::GitignoreBuilder;
use serde_json::Value;
use std::error::Error as StdError;

#[derive(Debug, Error)]
pub enum HelperError {
	#[error("IO error: {0}")]
	Io(#[from] io::Error),
	#[error("Serde error: {0}")]
	Serde(#[from] serde_json::Error),
	#[error("FromUtf8 error: {0}")]
	FromUtf8Error(#[from] string::FromUtf8Error),
	#[error("Other Error {0}")]
	FromString(String),
}

impl HelperError {
	pub fn msg<M: Into<String>>(msg: M) -> Self {
		HelperError::FromString(msg.into())
	}
}

pub fn has_specific_extension<P: AsRef<Path>>(path: P, ext: &str) -> bool {
	match path.as_ref().extension() {
		Some(os_str) => os_str == ext,
		None => false,
	}
}

pub fn config_get_dir(name: Option<&str>) -> Result<PathBuf, std::io::Error> {
	let xdg_config_home_env = env::var("XDG_CONFIG_HOME");
	let mut pb = if let Ok(config_home) = xdg_config_home_env {
		PathBuf::from(config_home)
	} else {
		let home_env = env::var("HOME");
		if let Ok(home) = home_env {
			let mut config_home = PathBuf::from(home);
			config_home.push(".config");
			config_home
		} else {
			return Err(std::io::Error::new(std::io::ErrorKind::Other, "XDG_CONFIG_HOME or HOME not found"))
		}
	};
	if let Some(app_name) = name {
		pb.push(app_name);
	}
	println!("config_get_dir() {}", pb.display());
	Ok(pb)
}

pub fn config_load<T: DeserializeOwned>(app_name: &str, config_name: &str) -> Result<T, HelperError> {
	let mut config_file = config_get_dir(Some(app_name))?;
	config_file.push(config_name.to_string() + ".json");
	read_from_json(&config_file)
}

pub fn config_save<T: Serialize>(app_name: &str, config_name: &str, object: &T) -> Result<(), HelperError> {
	let mut config_file = config_get_dir(Some(app_name))?;
	fs::create_dir_all(&config_file)?;
	config_file.push(config_name.to_string() + ".json");
	save_to_json(&config_file, object)
}

pub fn read_from_json<T: DeserializeOwned>(file_path: impl AsRef<Path>) -> Result<T, HelperError> {
	let mut file = File::open(file_path.as_ref())?;
	let mut content = String::new();
	file.read_to_string(&mut content)?;
	let parsed_json: T = serde_json::from_str(&content)?;
	Ok(parsed_json)
}

pub fn save_to_json<T: Serialize>(file_path: impl AsRef<Path>, object: &T) -> Result<(), HelperError> {
	let serialised = serde_json::to_string_pretty(&object)?;
	let mut file = OpenOptions::new()
		.read(true)
		.write(true)
		.create(true)
		.truncate(true)
		.open(file_path.as_ref())?;
	writeln!(file, "{}", &serialised)?;
	Ok(())
}

pub fn list_files<F>(dir: &Path, mut accept: F, depth: usize) -> Result<Vec<PathBuf>, io::Error> where F: FnMut(&Path) -> Option<PathBuf> {
	let mut files_list = Vec::new();
	let mut stack = Vec::new();
	stack.push((dir.to_path_buf(), 0));

	while let Some((current_dir, current_depth)) = stack.pop() {
		for entry in fs::read_dir(current_dir)? {
			let curr_entry = entry?;
			let path = curr_entry.path();
			let file_type = curr_entry.file_type()?;
			if current_depth < depth {
				if file_type.is_dir() {
					stack.push((path.clone(), current_depth + 1));
				}
				if let Some(result_path) = accept(&path) {
					files_list.push(result_path)
				}
			}
		}
	}
	Ok(files_list)
}

pub fn make_gitignore_matcher(gitignore_contents: &str,) -> impl Fn(&Path) -> bool {
	let mut builder = GitignoreBuilder::new("");

	for line in gitignore_contents.lines() {
		builder.add_line(None, line).unwrap();
	}

	let gitignore = builder.build().unwrap();

	move |path: &Path| {
		gitignore
			.matched(path, path.is_dir())
			.is_ignore()
	}
}

pub fn make_gitaccept_matcher(gitignore_contents: &str,) -> impl Fn(&Path) -> Option<PathBuf> + use<> {
	let mut builder = GitignoreBuilder::new("");

	for line in gitignore_contents.lines() {
		builder.add_line(None, line).unwrap();
	}

	let gitignore = builder.build().unwrap();

	move |path: &Path| -> Option<PathBuf> {
		if !gitignore
			.matched(path, path.is_dir())
			.is_ignore() {
			Some(PathBuf::from(path))
		} else {
			None
		}
	}
}

pub fn extract_zip_file_with_password(extractor: &str, dest_path: &Path, file_path: &Path, password: &str) -> Result<(), HelperError> {
	let password_arg = "-p".to_owned() + &password;
	let file_arg = file_path.to_str().unwrap();
	let dest_arg = "-o".to_owned() + dest_path.to_str().unwrap();
	println!("Extracting {} with password: {}", &file_arg, &password_arg);
	let process = match process::Command::new(extractor)
			.args(&["x", "-y", &dest_arg, &password_arg, &file_arg])
			.spawn() {
		Ok(process) => process,
		Err(err) => return Err(HelperError::Io(err)),
	};
	let output = match process.wait_with_output() {
		Ok(output) => output,
		Err(err) => return Err(HelperError::Io(err)),
	};
	let stdout = match std::string::String::from_utf8(output.stdout) {
		Ok(stdout) => stdout,
		Err(err) => return Err(HelperError::FromUtf8Error(err)),
	};
	let stderr = match std::string::String::from_utf8(output.stderr) {
		Ok(stderr) => stderr,
		Err(err) => return Err(HelperError::FromUtf8Error(err)),
	};
	println!("{}", stdout);
	eprintln!("{}", stderr);
	Ok(())
}

pub fn sanitise_filename(input: &str) -> String {
	input.chars().map(|x| match x {
		' ' => '_',
		':' => '_',
		'/' => '_',
		'\\' => '_',
		'&' => '_',
		'$' => '_',
		'!' => '_',
		'*' => '_',
		'|' => '_',
		_ => x,
	}).collect()
}

const MAX_READ_BYTES: usize = 32_768;

pub trait FromInputBytes: Sized {
	fn from_bytes(bytes: Vec<u8>) -> Result<Self, HelperError>;
}

impl FromInputBytes for Vec<u8> {
	fn from_bytes(bytes: Vec<u8>) -> Result<Self, HelperError> {
		Ok(bytes)
	}
}

impl FromInputBytes for String {
	fn from_bytes(bytes: Vec<u8>) -> Result<Self, HelperError> {
		Ok(String::from_utf8(bytes)?)
	}
}

pub fn read_stdin<T>() -> Result<T, HelperError>
where
	T: FromInputBytes,
{
	let mut stdin = io::stdin();

	let mut buffer = Vec::with_capacity(MAX_READ_BYTES);
	stdin.by_ref().take(MAX_READ_BYTES as u64).read_to_end(&mut buffer)?;

	if buffer.len() == buffer.capacity() {

		let mut extra = [0u8; 1];
		let extra_read = stdin.read(&mut extra)?;
	
		if extra_read != 0 {
			return Err(HelperError::msg("Input too large"));
		}

	}

	T::from_bytes(buffer)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
	Normal,
	PossibleOpen,
	InKey,
	PossibleClose,
}

pub struct TemplateProcessor {
	replacements: HashMap<String, String>,
}

impl TemplateProcessor {
	pub fn new() -> Self {
		Self {
			replacements: HashMap::new(),
		}
	}

	pub fn with_replacements(replacements: HashMap<String, String>) -> Self {
		Self { replacements }
	}

	pub fn add_replacement(&mut self, key: String, value: String) {
		self.replacements.insert(key, value);
	}

	pub fn remove_replacement(&mut self, key: &str) -> Option<String> {
		self.replacements.remove(key)
	}

	pub fn get_replacement(&self, key: &str) -> Option<&String> {
		self.replacements.get(key)
	}

	pub fn replacements(&self) -> &HashMap<String, String> {
		&self.replacements
	}

	pub fn process_template(&self, template: &str) -> String {
		let mut output = String::new();
		let mut state = State::Normal;
		let mut current_key = String::new();
		
		for ch in template.chars() {
			match state {
				State::Normal => {
					if ch == '{' {
						state = State::PossibleOpen;
					} else {
						output.push(ch);
					}
				}
				State::PossibleOpen => {
					if ch == '%' {
						state = State::InKey;
						current_key.clear();
					} else {
						output.push('{');
						output.push(ch);
						state = State::Normal;
					}
				}
				State::InKey => {
					if ch == '%' {
						state = State::PossibleClose;
					} else {
						current_key.push(ch);
					}
				}
				State::PossibleClose => {
					if ch == '}' {
						// Found complete tag: {% key %}
						let key = current_key.trim();
						if let Some(replacement) = self.replacements.get(key) {
							output.push_str(replacement);
						} else {
							// Key not found, output original tag
							output.push_str("{%");
							output.push_str(key);
							output.push_str("%}");
						}
						state = State::Normal;
					} else {
						// Not a closing brace, so the '%' was part of the key
						current_key.push('%');
						current_key.push(ch);
						state = State::InKey;
					}
				}
			}
		}
		
		match state {
			State::PossibleOpen => {
				output.push('{');
			}
			State::InKey => {
				output.push_str("{%");
				output.push_str(&current_key);
			}
			State::PossibleClose => {
				output.push_str("{%");
				output.push_str(&current_key);
				output.push('%');
			}
			State::Normal => {}
		}
		
		output
	}
}

/// Move a file from `src` to `dst`.
/// - First tries `fs::rename` (fast, atomic on same filesystem).
/// - If that fails (commonly cross-filesystem), falls back to copying then removing the source.
/// - Tries to preserve file permissions where possible.
///
/// Returns `Ok(())` on success or the last encountered `io::Error`.
pub fn move_file_fallback(src: &Path, dst: &Path) -> io::Result<()> {
	// Fast path: try rename first
	match fs::rename(src, dst) {
		Ok(()) => return Ok(()),
		Err(_) => {
			// If rename failed for some reason other than cross-device, we still try fallback.
			// We'll keep the rename error only if fallback also fails, to surface the most relevant error.
			// Proceed to copy+remove fallback below.
			let copy_result = copy_with_permissions(src, dst);
			match copy_result {
				Ok(()) => {
					// Remove source only after successful copy
					if let Err(remove_err) = fs::remove_file(src) {
						// Attempt to clean up the partially-copied dst on failure to remove source.
						let _ = fs::remove_file(dst);
						return Err(remove_err);
					}
					return Ok(());
				}
				Err(copy_err) => {
					// Return the copy error; if you prefer the original rename error instead, return rename_err.
					return Err(copy_err);
				}
			}
		}
	}
}

fn copy_with_permissions(src: &Path, dst: &Path) -> io::Result<()> {
	// Ensure parent directory of dst exists (or let copy fail)
	if let Some(parent) = dst.parent() {
		fs::create_dir_all(parent)?;
	}

	// Perform copy (streams content)
	fs::copy(src, dst)?;

	// Try to preserve permissions; ignore if not supported on platform
	if let Ok(metadata) = fs::metadata(src) {
		let perm = metadata.permissions();
		let _ = fs::set_permissions(dst, perm);
	}

	Ok(())
}

pub fn wrap_line(line: &str, max_line_length: usize) -> String {
	line
		.lines()
		.map(|single_line| wrap_single_line(single_line, max_line_length).join("\n"))
		.collect::<Vec<_>>()
		.join("\n")
}

pub fn wrap_single_line(mut line: &str, max_line_length: usize) -> Vec<&str> {
	let mut result: Vec<&str> = Vec::new();

	while line.chars().count() > max_line_length {
		let mut last_space_byte = None;
		let mut split_byte = None;

		for (char_idx, (byte_idx, ch)) in line.char_indices().enumerate() {
			if char_idx == max_line_length {
				split_byte = Some(byte_idx);
				break;
			}
			if ch == ' ' {
				last_space_byte = Some(byte_idx);
			}
		}

		match last_space_byte {
			Some(space_byte) => {
				result.push(&line[..space_byte]);
				line = &line[space_byte + 1..];
			}
			None => {
				let split = split_byte.expect("split index must exist");
				result.push(&line[..split]);
				line = &line[split..];
			}
		}
	}

	result.push(line);
	result
}

pub fn read_file(filename: &str, start_line_number: usize, line_count_limit: usize, max_line_len: usize, show_line_numbers: bool) -> Result<String, String> {
	let content = fs::read_to_string(&filename).map_err(|e| e.to_string())?;
	let start = start_line_number;
	if start == 0 {
		return Err("line_start must be >= 1".into());
	}

	let lines: Vec<&str> = content.lines().flat_map(|line| wrap_single_line(line, max_line_len)).collect();
	if line_count_limit == 0 {
		return Err("line_count_limit must be >= 1".into());
	}
	let limit = line_count_limit - 1;

	let start_idx = start.saturating_sub(1);
	let end_idx = (start + limit).min(lines.len()).min(1000);

	let mut result = String::new();

	for (i, line) in lines[start_idx..end_idx].iter().enumerate() {
		if show_line_numbers {
			result.push_str(&format!("{:>}: {}\n", start_idx + i + 1, line));
		} else {
			result.push_str(line);
			result.push('\n');
		}
	}

	Ok(result)
}

pub struct EditReplacementLine {
	pub start_line: usize,
	pub line_count: usize,
}

pub fn edit_file_lines(
	filename: &str,
	old_string: &str,
	new_string: &str,
	replace_all: bool,
) -> Result<Vec<EditReplacementLine>, String> {
	let replacements = edit_file(
		filename,
		old_string.as_bytes(),
		new_string.as_bytes(),
		replace_all,
	)?;

	if replacements.is_empty() {
		return Ok(Vec::new());
	}

	// Read the resulting file.
	let contents = fs::read(filename)
		.map_err(|e| format!("failed to read {filename}: {e}"))?;

	// Collect newline positions.
	let mut newlines = Vec::new();
	for (i, &b) in contents.iter().enumerate() {
		if b == b'\n' {
			newlines.push(i);
		}
	}

	let mut result = Vec::with_capacity(replacements.len());
	let replacement_line_count = new_string.lines().count();

	for replacement in replacements {
		// Count newlines before the replacement offset.
		let line = match newlines.binary_search(&replacement.start) {
			Ok(idx) => idx + 1,
			Err(idx) => idx + 1,
		};

		result.push(EditReplacementLine {
			start_line: line,
			line_count: replacement_line_count,
		});
	}

	Ok(result)
}

pub struct EditReplacementByteLoc {
	/// Byte offset in the resulting file.
	pub start: usize,
	/// Length of the inserted bytes.
	pub len: usize,
}

pub fn edit_file(
	filename: &str,
	old_string: &[u8],
	new_string: &[u8],
	replace_all: bool,
) -> Result<Vec<EditReplacementByteLoc>, String> {
	if old_string.is_empty() {
		return Err("old_string may not be empty".into());
	}

	let input = fs::read(filename)
		.map_err(|e| format!("failed to read {filename}: {e}"))?;

	// Find matches in the original buffer.
	let mut matches = Vec::new();
	let mut pos = 0;

	while pos + old_string.len() <= input.len() {
		if &input[pos..pos + old_string.len()] == old_string {
			matches.push(pos);

			if !replace_all {
				break;
			}

			pos += old_string.len();
		} else {
			pos += 1;
		}
	}

	if matches.len() == 0 {
		return Err("No matches found".to_string())
	}

	let old_len = old_string.len();
	let new_len = new_string.len();

	let replacement_count = matches.len();

	let final_size = if new_len >= old_len {
		input.len() + (new_len - old_len) * replacement_count
	} else {
		input.len() - (old_len - new_len) * replacement_count
	};

	let mut output = Vec::with_capacity(final_size);
	let mut replacements = Vec::with_capacity(replacement_count);

	let mut src_cursor = 0;
	let mut dst_cursor = 0;

	for &match_pos in &matches {
		// Copy unchanged bytes.
		output.extend_from_slice(&input[src_cursor..match_pos]);
		dst_cursor += match_pos - src_cursor;

		// Record offset in resulting file.
		replacements.push(EditReplacementByteLoc {
			start: dst_cursor,
			len: new_len,
		});

		// Insert replacement.
		output.extend_from_slice(new_string);
		dst_cursor += new_len;

		src_cursor = match_pos + old_len;
	}

	// Copy remainder.
	output.extend_from_slice(&input[src_cursor..]);

	debug_assert_eq!(output.len(), final_size);

	fs::write(filename, &output)
		.map_err(|e| format!("failed to write {filename}: {e}"))?;

	Ok(replacements)
}

pub struct WriteSuccess {
	pub bytes: usize,
}

pub fn write_file(path: &str, content: &str) -> Result<WriteSuccess, String> {
	// Attempt to create (or truncate) the file at the given path
	let mut file = File::create(path).map_err(|e| format!("Failed to create file: {}", e))?;
	let bytes_to_write = content.as_bytes();
	file.write_all(bytes_to_write).map_err(|e| format!("Failed to write to file: {}", e))?;
	Ok(WriteSuccess {
		bytes: bytes_to_write.len(),
	})
}

/// Converts a sequence of concatenated JSON objects into a valid JSON array.
///
/// Example input:
///
/// {"name":"jeff","value":"}{hello"}{"name":"robin","value":"goodbye}{"}
///
/// Example output:
///
/// [{"name":"jeff","value":"}{hello"},{"name":"robin","value":"goodbye}{"}]
///
/// This implementation:
/// - handles escaped quotes inside strings,
/// - handles escaped backslashes,
/// - handles nested objects,
/// - ignores braces inside JSON strings,
/// - optionally tolerates top-level commas and brackets,
/// - validates each extracted object using serde_json.
pub fn concatenated_objects_to_json_array(input: &str) -> Result<String, Box<dyn StdError>> {
	let mut objects: Vec<&str> = Vec::new();

	// Current brace nesting depth. 0 means we are between objects.
	let mut depth: usize = 0;

	// Whether we are currently inside a JSON string.
	let mut in_string = false;

	// Whether the previous character inside a string was a backslash.
	let mut escape = false;

	// Byte index where the current top-level object started.
	let mut start: Option<usize> = None;

	for (idx, ch) in input.char_indices() {
		// Between top-level objects.
		if depth == 0 {
			match ch {
				'{' => {
					depth = 1;
					in_string = false;
					escape = false;
					start = Some(idx);
				}

				// Tolerate separators/wrappers commonly seen in malformed input:
				//   {"a":1},{"b":2}
				//   [{"a":1},{"b":2}]
				',' | '[' | ']' => {}

				c if c.is_whitespace() => {}

				_ => {
					return Err(format!(
						"unexpected character {:?} at byte offset {} outside JSON object",
						ch, idx
					)
					.into());
				}
			}

			continue;
		}

		// Inside the current object.
		if in_string {
			if escape {
				// This character is escaped by the previous backslash.
				escape = false;
			} else if ch == '\\' {
				escape = true;
			} else if ch == '"' {
				in_string = false;
			}

			continue;
		}

		// Outside strings, structural characters matter.
		match ch {
			'"' => {
				in_string = true;
			}
			'{' => {
				depth += 1;
			}
			'}' => {
				depth -= 1;

				if depth == 0 {
					let start_idx = match start.take() {
						Some(s) => s,
						None => {
							return Err(
								"internal error: object ended without a recorded start".into()
							)
						}
					};

					let end = idx + ch.len_utf8();
					let object_text = &input[start_idx..end];

					// Validate that the extracted slice is really a JSON object.
					// If you trust the input and want maximum speed, you can remove
					// this validation step.
					let parsed: Value = serde_json::from_str(object_text)?;
					if !matches!(parsed, Value::Object(_)) {
						return Err(format!(
							"value starting at byte offset {} is not a JSON object",
							start_idx
						)
						.into());
					}

					objects.push(object_text);
				}
			}
			_ => {}
		}
	}

	if depth != 0 {
		return Err("unterminated JSON object".into());
	}

	Ok(format!("[{}]", objects.join(",")))
}

