// TODO: Fix the compiler error.
fn main() {
    let mut x = 3; // since i can't change line 6, can't shadow
    // must set x to be mutable
    println!("Number {x}");

    x = 5; // Don't change this line
    println!("Number {x}");
}
