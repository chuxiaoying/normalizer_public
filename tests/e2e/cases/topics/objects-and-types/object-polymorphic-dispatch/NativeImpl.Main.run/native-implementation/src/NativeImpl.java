interface A { int get(int x); }

class Impl implements A { public native int get(int x); }

class Main {
    static final Main INSTANCE = new Main();

    int run(int x) { return new Impl().get(x); }
}
