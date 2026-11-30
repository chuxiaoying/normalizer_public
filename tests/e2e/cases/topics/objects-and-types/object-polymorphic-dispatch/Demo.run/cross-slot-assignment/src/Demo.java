class Box<A, B> {
    final A first;
    final B second;

    Box(A first, B second) { this.first = second; this.second = first; }
}

class Demo {
    static int run(int x) { Box<String, Integer> box = new Box<String, Integer>("a", 1); return x; }
}
