#[no_mangle]
pub extern "C" fn my_lib_add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_adds() {
        assert_eq!(my_lib_add(2, 3), 5);
    }
}
