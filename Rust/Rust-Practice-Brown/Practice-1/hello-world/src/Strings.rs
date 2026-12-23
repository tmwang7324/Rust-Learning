

/* 
    Strings are growable, collections of UTF-8 bytes 
    - stored on the heap
    - wrapped around a vector of bytes 
    - mutable
    
   
*/
pub fn String_example() -> () {
    let s = "hello".to_string();
    let t = String::from("hello");
    let mut u = String::new();
    u.push_str("hello");

    assert_eq!(s, t);
    assert_eq!(u, t);
    println!("{} from String_example", s);
    
}



pub fn String_mutations(u: &mut String) {
    let mut s = String::from("hello");
    s.push_str(" world!");
    s.push('!');
    assert_eq!(s, "hello world!");
    let t = s.clone() + " world!"; // each + is a heap allocation
               // s is also moved
    assert_eq!(t, "hello world!");
    if let Some(st) = s.pop() {  // pop last char of s which should be !
        println!("popped {}", st);
    } else {
        println!("s is empty");
    }
    assert_eq!(s, "hello world");
    s.replace("world", "there!");
    assert_eq!(s, "hello there!"); // replaced world in s
    
    u.replace_range(0..2, "hi");
    assert_eq!(u, "hi");

} 

// pub fn 
/* 
    &strs are references to string slices
    - They are immutable by default.
    - They are often used for function parameters.
    - can be converted to String using .to_string() and converted back with &str
    - can be returned from functions as well
*/
pub mod strs {
    pub fn str_trim(s: &String) -> &str {
        s.trim()
    }

    pub fn first_two_slice(s: &String) -> &str {
        &s[0..2] // by bytes
    }

    pub fn String_to_str(s: &String) -> &str {
        &s[..]
    }

    pub fn call_string_example() {
        super::String_example();
    }
}


// fn main() {
//     string_example();
// }
