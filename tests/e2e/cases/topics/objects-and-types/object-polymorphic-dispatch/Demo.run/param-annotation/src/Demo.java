class Box<T> {
    final T value;

    Box(@Deprecated T value) { this.value = value; }
}

class Demo {
    static int run(int x) { Box<String> box = new Box<String>("a"); return x; }
}
