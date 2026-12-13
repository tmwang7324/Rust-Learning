/*
    device-report checklist

    Model
    [x] State enum
    [x] Device struct that owns its label and has a State
    [x] Constructor
    [x] report: only borrows the device
    [x] rename: changes the label, caller keeps the device
    [x] Exhaustive match on State, no `_`
    [x] State-to-text mapping that a test can check

    Borrowing functions (standalone, outside impl)
    [x] Read a label without taking or changing it
    [x] Change a caller's owned label
    [x] Return a trimmed slice of an input string, no new String

    Other
    [x] Tiny Option example handling Some and None
    [x] Assertion: label is updated after rename
    [x] Assertion: each state maps to the right text

    main.rs
    [x] Create a device, print report, rename, print report again

    To do and explain
    [x] Cause an overlapping-borrow error, fix it, note it in a comment
    [x] Explain every function signature aloud
*/

#[derive(Debug)]
pub enum State {
    Ready,
    Busy,
    Offline,
}

impl State {
    fn state(&self) -> &str {
        match self {
            State::Ready => "Ready",
            State::Busy => "Busy",
            State::Offline => "Offline",
        }
    }
    
    // fn state(&self) -> () {
    //     match self {
    //         State::Ready => println!("Ready"),
    //         // State::Busy => println!("Busy"),
    //         // State::Offline => println!("Offline"),
    //         _ => println!("Not Ready"),
    //     }
    // }
}
#[derive(Debug)]
pub struct Device {
    label: String,
    state: State
}

impl Device {
    pub fn device(label: String, state: State) -> Self {
        Self { label, state }
    }
}
impl Device {
    pub fn report(&self) -> () {
        println!("Device: {}", self.label);
        self.state();
        // self.state.state()
    }

    pub fn rename(&mut self, new_label: &String) {
        self.label = new_label.to_string();
    }
    fn state(&self) -> () {
        match self.state {
            State::Ready => println!("Ready"),
            State::Busy => println!("Busy"),
            State::Offline => println!("Offline"),
        }
    }
}


pub fn read_label(label: &String) -> () {
    println!("{:?}", label);
} 


pub fn change_label(old_label: Option<&mut String>, label: String) -> () {
    
    // if let Some(old) = old_device {
    //     old.label = label;
    // } else {
    //     println!("No device");
    // }

    if let Some(old) = old_label {
        *old = label;
    } else {
        println!("No label");
    }
}

pub fn trim_label(label: &String) -> &str {
    &label[0..2]
}

fn overlapping_borrow() {
    let mut v = vec![1, 2, 3];
    let r = &mut v; // mutable borrow of v
    let r2= &v; // immutable borrow of v
    // r.push(5); // actually uses the mutable borrow, which conflicts with r2
    
    // if r and r2 both are immutable borrows, it doesn't matter which one is used first
    println!("{:?}", r2); 
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_label_update() {
        let label = String::from("dev");
        let mut d = Device::device(label, State::Ready);
        let new_label = String::from("dev2");
        d.rename(&new_label);
        assert_eq!(d.label, new_label);

    }
    #[test]
    fn test_enum() {
        let d = Device::device(String::from("dev"), State::Ready);
        assert_eq!(d.state.state(), "Ready");
        let s2 = State::Busy;
        assert_eq!(s2.state(), "Busy");
        let s3 = State::Offline;
        assert_eq!(s3.state(), "Offline");


    }
}
