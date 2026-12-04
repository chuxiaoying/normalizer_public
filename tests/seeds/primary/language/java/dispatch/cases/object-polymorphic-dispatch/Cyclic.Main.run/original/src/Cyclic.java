interface A { int get(int x); }

interface B extends A { }

class Impl implements A { public int get(int x) { return x; } }

class Main {
    static final Main INSTANCE = new Main();

    int run(int x) { return new Impl().get(x); }
}
