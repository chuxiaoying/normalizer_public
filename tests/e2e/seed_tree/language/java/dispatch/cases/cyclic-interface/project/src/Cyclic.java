interface A extends B { }
interface B extends A { }

class Impl implements A { }

class Main {
    static final Main INSTANCE = new Main();
    int run(int x) { return x; }
}
