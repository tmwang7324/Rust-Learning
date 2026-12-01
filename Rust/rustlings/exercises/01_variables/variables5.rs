fn main() {
    let number = "T-H-R-E-E"; // Don't change this line
    println!("Spell a number: {number}");

    // TODO: Fix the compiler error by changing the line below without renaming the variable.
    let number: u32 = 3; // example of shadowing but not using the previous number value 
    println!("Number plus two is: {}", number + 2);
}
