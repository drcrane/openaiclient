use serde_json;
//use super::files::{FileLibrary, WriteArgs, ReadArgs, EditArgs, MultiEditArgs};
//use super::todo::{TodoLibrary, TodoRequest};
//pub mod todo;
//pub mod files;
pub mod files;
use self::files::{FileTool, ReadArgs, EditArgs, WriteArgs};
pub mod executor;
use self::executor::{Executor, ExecuteArgs};

pub struct Dispatcher {
}

impl Dispatcher {
	pub async fn dispatch(&mut self, function_name: &str, arguments: &str) -> Result<String, String> {
		match function_name {
			"read" => {
				// Here we try and parse more than one file read request...
				let mut res = "".to_string();
				let arguments = arguments.trim_start();

				let args: Vec<ReadArgs> = if arguments.starts_with('[') {
					serde_json::from_str(arguments).map_err( |e| "read_args err[] ".to_owned() + &e.to_string() )?
				} else {
					serde_json::Deserializer::from_str(arguments).into_iter::<ReadArgs>().collect::<Result<Vec<_>, _>>().map_err( |e| "read_args err{} ".to_owned() + &e.to_string() )?
				};
				for read_args in args { //serde_json::Deserializer::from_str(arguments).into_iter::<ReadArgs>() {
					//let read_args = read_args.map_err( |e| "read_args err ".to_owned() + &e.to_string() )?;
					res += &FileTool::read(read_args)?;
				}
				Ok(res)
			},
			"edit" => {
				match serde_json::from_str::<EditArgs>(arguments) {
					Ok(args) => {
						FileTool::edit(args)
					},
					Err(err) => {
						Err(err.to_string())
					},
				}
			},
			"write" => {
				// Here we try and parse more than one file write request...
				let mut res = "".to_string();
				for write_args in serde_json::Deserializer::from_str(arguments).into_iter::<WriteArgs>() {
					let write_args = write_args.map_err( |e| e.to_string() )?;
					let args_string = serde_json::to_string(&write_args).map_err( |e| e.to_string() )?;
					res += &FileTool::write(write_args)?;
				}
				Ok(res)
			},
			"execute" => {
				match serde_json::from_str::<ExecuteArgs>(arguments) {
					Ok(args) => {
						let result = Executor::execute(args).await?;
						Ok(serde_json::to_string(&result).map_err(|err| err.to_string())?)
					},
					Err(err) => {
						Err(err.to_string())
					},
				}
			},
			_ => Err(format!("Unknown function: {}", function_name))
		}
	}

}
