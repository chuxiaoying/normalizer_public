interface A { int get(int x); }

interface B { String get(int x); }

class Impl implements A, B { }

class Main {
    static final Main INSTANCE = new Main();

    int run(int x) { return 0; }
}
