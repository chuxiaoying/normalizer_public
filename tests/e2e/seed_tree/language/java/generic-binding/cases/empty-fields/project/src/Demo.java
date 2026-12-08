class Box<T> {
    Box() { }
}

class Demo {
    static int run(int x) { Box<String> box = new Box<>(); return box == null ? 0 : x; }
}
