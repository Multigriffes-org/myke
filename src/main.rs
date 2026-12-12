use log::{error, info};
use std::{env, path::PathBuf, process::Command};

use myke::{
    file::SourceFile,
    func::{compile, compute_dependencies_par, compute_need_rebuild_path, link},
    path::{Path as PathTrait, SourcePath},
};

fn print_help() {
    println!("Usage: myke (build|run) [Option] <File>");
    println!("Option:");
    println!("\t-r --release");
    println!("\t-g --debug");
    println!("By default it's a debug build");
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    //____________Argument parsing_____________
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        print_help();
        return;
    }

    let mut run_mode = false;
    let mut debug_mode = true;
    let mut path_index = 0;

    match args.get(1) {
        None => {
            print_help();
            return;
        }
        Some(mode) => match mode.as_str() {
            "build" => {}
            "run" => run_mode = true,
            _ => {
                print_help();
                return;
            }
        },
    }

    for i in 2..args.len() {
        match args.get(i) {
            None => {
                print_help();
                return;
            }
            Some(arg) => match arg.as_str() {
                "-r" | "--release" => debug_mode = false,
                "-g" | "--debug" => debug_mode = true,
                _ => {
                    path_index = i;
                    break;
                }
            },
        }
    }

    if debug_mode {
        println!("Debug mode");
    } else {
        println!("Release mode");
    }

    if path_index == 0 {
        print_help();
        return;
    }

    //_________________________________________
    let Ok(input_path) = PathBuf::from(&args[path_index].trim_matches('"')).canonicalize() else {
        error!("Can't find initial path, stopping...");
        return;
    };

    let Ok(mut main_file) = SourceFile::try_new(&SourcePath::from(input_path), &None) else {
        error!("Can't find initial path, stopping...");
        return;
    };

    main_file.update_object_path(debug_mode);

    let Ok((mut source_file_list, binary_path)) = compute_dependencies_par(main_file, debug_mode)
    else {
        error!("Error in dependencies searching, stopping...");
        return;
    };

    let (need_build_tuple_list, all_last_modified) =
        compute_need_rebuild_path(&mut source_file_list);

    if compile(need_build_tuple_list, debug_mode).is_err() {
        error!("Error in compilation process, stopping...");
        return;
    }

    let link_exit_code = match binary_path.path().metadata() {
        Ok(metadata) => match metadata.modified() {
            Ok(binary_last_modified) if binary_last_modified >= all_last_modified => {
                info!("No need to link again");
                0
            }
            _ => link(&source_file_list, &binary_path),
        },
        Err(_) => link(&source_file_list, &binary_path),
    };

    if link_exit_code == 0 && run_mode {
        let mut run_command = Command::new(&binary_path.path());
        run_command.args(&args[path_index + 1..]);
        match run_command.status() {
            Err(err) => {
                error!("Can't launch program: {err}");
                return;
            }
            _ => {}
        };
    }
}
