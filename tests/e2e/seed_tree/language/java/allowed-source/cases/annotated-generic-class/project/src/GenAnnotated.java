@Deprecated
class Box<T> {
    final T value;
    Box(T value) { this.value = value; }
}

class GenAnnotated {
    static int run(int x) {
        Box<String> box = new Box<String>("a");
        return x;
    }
}
