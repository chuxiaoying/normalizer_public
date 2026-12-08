class Box<T> {
    final T value;
    Box(T value) { this.value = value; }
}
class Entry {
    static boolean run(String value) {
        Box<String> left = new Box<>(value);
        Box<String> right = left;
        return left == right;
    }
}
