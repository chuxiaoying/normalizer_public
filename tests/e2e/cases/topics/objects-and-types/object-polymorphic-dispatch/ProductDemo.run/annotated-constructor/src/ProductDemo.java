class Box<T> {
    final T value;

    @Deprecated
    Box(T value) { this.value = value; }
}

class ProductDemo {
    static int run(int x) {
        Box<String> box = new Box<String>("a");
        return x;
    }
}
