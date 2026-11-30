interface A { int get(int x); }

interface B { int get(int x); }

class Impl implements A, B { public int get(int x) { return x; } }

class Main {
    static final Main INSTANCE = new Main();

    int run(int x) { return new Impl().get(x); }
}
