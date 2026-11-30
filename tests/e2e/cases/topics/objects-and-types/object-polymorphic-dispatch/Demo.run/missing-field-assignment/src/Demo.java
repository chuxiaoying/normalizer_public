class Box<T> {
    final T first;
    final T second;

    Box(T first, T second) { this.first = first; }
}

class Demo {
    static int run(int x) { Box<String> box = new Box<String>("a", "b"); return x; }
}
