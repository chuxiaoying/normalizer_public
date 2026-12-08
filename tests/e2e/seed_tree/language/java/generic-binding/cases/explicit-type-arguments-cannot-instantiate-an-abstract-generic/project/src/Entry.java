abstract class Box<T> {
    T value;
    Box(T initial) {this.value = initial;}
}
class Entry {
    static int run() {
        Box<String> value = new Box<String>("x");
        return value.value == null ? 0 : 1;
    }
}
