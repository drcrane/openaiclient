#![allow(dead_code)]
#![allow(unused_imports)]

use std::io;
use serde_derive::{Deserialize, Serialize};
use crate::helpers::{self, EditReplacementLine, make_gitignore_matcher, make_gitaccept_matcher};
use std::fs;
use std::path::{Path, PathBuf};
use regex::Regex;
//use helpers::make_gitaccept_matcher;

#[derive(Deserialize,Serialize)]
pub struct WriteArgs {
	pub path: String,
	pub content: String,
}

#[derive(Deserialize)]
pub struct ReadArgs {
	pub path: String,
	#[serde(default = "ReadArgs::default_offset")]
	pub offset: i32,
	#[serde(default = "ReadArgs::default_limit")]
	pub limit: i32,
	#[serde(rename = "addLoc", default = "ReadArgs::default_add_loc")]
	pub add_loc: bool,
}

impl ReadArgs {
	pub fn new() -> Self {
		ReadArgs{ path: "".to_string(), offset: 1, limit: 2000, add_loc: false }
	}
	pub fn default_offset() -> i32 {
		1
	}
	pub fn default_limit() -> i32 {
		2000
	}
	pub fn default_add_loc() -> bool {
		false
	}
}

#[derive(Deserialize)]
pub struct EditArgs {
	pub path: String,
	#[serde(rename = "oldString")]
	pub old_string: String,
	#[serde(rename = "newString")]
	pub new_string: String,
	#[serde(rename = "replaceAll", default = "EditArgs::default_replace_all")]
	pub replace_all: bool,
}

impl EditArgs {
	pub fn default_replace_all() -> bool {
		false
	}
}

pub struct FileTool;

impl FileTool {
	fn read_gitignore(dir: &Path) -> Result<Vec<Regex>, io::Error> {
		let gitignore_path = dir.join(".gitignore");
		if !gitignore_path.exists() {
			return Ok(Vec::new());
		}
		let contents = fs::read_to_string(gitignore_path)?;
		let mut patterns = Vec::new();
		for line in contents.lines() {
			if !line.starts_with('#') && !line.trim().is_empty() {
				let pattern = Regex::new(&format!("^{}$", line.trim())).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Invalid regex pattern"))?;
				patterns.push(pattern);
			}
		}
		Ok(patterns)
	}

	fn create_accept_function(dir: &Path) -> Result<impl Fn(&Path) -> Option<PathBuf>, io::Error> {
		Ok(|path: &Path| {
			match fs::metadata(&path) {
				Ok(metadata) => {
					if metadata.is_dir() {
						None
					} else {
						Some(PathBuf::from(path))
					}
				},
				Err(_) => {
					None
				},
			}
		})
	}

	pub fn read(args: ReadArgs) -> Result<String, String> {
		let offset: usize = args.offset.try_into().map_err(|e| "Cannot convert offset into usize".to_string())?;
		let limit: usize = args.limit.try_into().map_err(|e| "Cannot convert limit into usize".to_string())?;
		let add_loc: bool = args.add_loc.try_into().map_err(|e| "Cannot convert addLoc to bool".to_string())?;
		let file_contents = helpers::read_file(&args.path, offset, limit, 500, add_loc);
		match file_contents {
			Ok(content) => {
				let result = format!("<path>{}</path>\n<content>\n{}</content>\n", &args.path, &content);
				Ok(result)
			},
			Err(err) => {
				let mut ignore_path = PathBuf::new();
				ignore_path.push(&args.path);
				ignore_path.push(".gitignore");
				let ignore_spec = fs::read_to_string(ignore_path);
				let accept = match ignore_spec {
					Ok(spec) => {
						let mut spec_ = spec.to_string();
						spec_ += ".git/\n";
						make_gitaccept_matcher(&spec_)
					},
					Err(err) => {
						make_gitaccept_matcher("")
					},
				};
				let mut file_list: String = "".to_string();
				let dir = Path::new(&args.path);
				let files = helpers::list_files(dir, &accept, 2).unwrap();
				for file in files {
					match file.strip_prefix(dir) {
						Ok(remaining_path) => {
							if file.is_dir() {
								file_list = file_list + &remaining_path.display().to_string() + "/\n";
							} else {
								file_list = file_list + &remaining_path.display().to_string() + "\n";
							}
						},
						Err(err) => {
						}
					}
				}
				Ok(String::new() + "<directory>" + &args.path + "</directory>\n<files>\n" + &file_list + "</files>")
			},
		}
	}

	fn format_replacements(text: &str, hits: &[EditReplacementLine]) -> String {
		let lines: Vec<_> = text.lines().collect();
		let lines_above = 2;
		let lines_below = 2;

		if hits.is_empty() {
			return "".to_string();
		}

		let mut ranges = Vec::new();

		for line in hits {
			let start = line.start_line.saturating_sub(lines_above);
			let line_count = line.line_count.saturating_sub(1);
			let end = (line.start_line + line_count + lines_below).min(lines.len() - 1);
			ranges.push((start, end));
		}

		// Merge overlapping/adjacent ranges.
		let mut merged = Vec::new();
		let mut current = ranges[0];

		for range in ranges.into_iter().skip(1) {
			if range.0 <= current.1 + 1 {
				current.1 = current.1.max(range.1);
			} else {
				merged.push(current);
				current = range;
			}
		}

		merged.push(current);
		let mut replacements = String::new();
		let mut replacement_count = 0;

		for (start, end) in merged {
			replacements.push_str("<replacement>\n");

			for line_no in start..=end {
				replacements.push_str(&format!("{}: {}\n", line_no + 1, lines[line_no]));
			}

			replacements.push_str("</replacement>");
			replacement_count = replacement_count + 1;
			if replacement_count < hits.len() {
				replacements.push('\n');
			}
		}

		replacements
	}

	pub fn edit(args: EditArgs) -> Result<String, String> {
		// Assuming helpers::edit_file takes path, old_string, new_string, and replace_all
		let edit_result = helpers::edit_file_lines(&args.path, &args.old_string, &args.new_string, args.replace_all);
		match edit_result {
			Ok(updated_content) => {
				let contents = fs::read(&args.path)
					.map_err(|e| format!("failed to read {}: {e}", args.path))?;
				let file_lines = String::from_utf8(contents.to_vec())
					.map_err(|e| format!("failed to convert file contents to utf-8: {e}"))?;
				Ok(format!("File Path: {}\nTotal Replacements: {}\n{}\n",
					&args.path, updated_content.len(), Self::format_replacements(&file_lines, &updated_content)))
			}
			Err(e) => {
				Err(e)
			}
		}
	}

	pub fn write(args: WriteArgs) -> Result<String, String> {
		let write_result = helpers::write_file(&args.path, &args.content);
		match write_result {
			Ok(success) => {
				Ok(format!("File Path: {}\n<result>Success, written {} bytes</result>", &args.path, success.bytes))
			},
			Err(e) => {
				Err(e)
			},
		}
	}
}

