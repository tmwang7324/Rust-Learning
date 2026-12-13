/* Error Handling
    - use Result and Option types
        - Result<T, E> for recoverable errors
        - Option<T> means "might be absent."  
    - handle errors with match or unwrap

*/
enum PortError {
    Empty,
    NotANumber,
    OutOfRange,
}

fn parse_port(s: &str) -> Result<u16, PortError> {
    if s.is_empty() {
        return Err(PortError::Empty);
    }
    let n: u16 = s.parse().map_err(|_| PortError::NotANumber)?;
    Ok(0)
}