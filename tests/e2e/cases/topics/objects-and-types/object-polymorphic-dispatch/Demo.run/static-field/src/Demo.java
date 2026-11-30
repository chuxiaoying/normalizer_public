class Box<T> {
    static T value;

    Box(T value) { this.value = value; }
}

class Demo {
    static int run(int x) { Box<String> box = new Box<String>("a"); return x; }
}
