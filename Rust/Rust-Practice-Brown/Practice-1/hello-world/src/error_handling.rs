/* Error Handling
    - use Result and Option types
        - Result<T, E> for recoverable errors
        - Option<T> means "might be absent."  
        - unwrap calls panic! on None (Option) or Err (Result)
        - expect is like unwrap but with a message
    - handle errors with match or unwrap
    - The Box<dyn Error> type is a trait object for "any kind of error" 

*/

// use std::error::Error;
use std::fs::File;
use std::io::{self, Read};

enum PortError {
    Empty,
    NotANumber,
    OutOfRange,
}

impl From<io::Error> for PortError { // convert io error to enum
    fn from(e: io::Error) -> Self {
        match e {
            _ => PortError::NotANumber,
        }
    }
}





pub mod handling {
    use super::*;
    pub fn read_username_from_file(path: &str) -> Result<String, io::Error> {
        let username_file_result = File::open(path);
        // let mut username_file = match username_file_result {
        //     Ok(f) => f,
        //     Err(e) => return Err(e),
        // };
        // let mut s = String::new();
        // match username_file.read_to_string(&mut s) {
        //     Ok(a) => Ok(s),
        //     Err(e) => return Err(e),
        // }
        let mut username_file = File::open(path)?;
        let mut s = String::new();
        username_file.read_to_string(&mut s)?;
        
        Ok(s)
    }


    fn last_char_of_first_line(text: &str) -> Option<char> {
        text.lines().next()?.chars().last()
    }

    // fn parse_port(s: &str) -> Result<u16, PortError> {
    //     if s.is_empty() {
    //         Err(PortError::Empty)
    //         // return Err(PortError::Empty);
    //     }
    //     let n: u16 = s.parse()?;
    //     Ok(0)
    // }
}


pub mod parsing {
    use super::*;
    struct FileClass {
        name: String,
    }

    impl FileClass {
        pub fn file(name: &str) -> Self {
            if File::open(name).is_err() {
                panic!("file not found");
            }
            Self { name: name.to_string() }
        }
    }
}