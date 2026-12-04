interface Base { int get(int x); }

interface Left extends Base { }

interface Right extends Base { }

interface Both extends Left, Right { int get(int x); }

class Impl implements Both { public int get(int x) { return x; } }

class Main {
    static final Main INSTANCE = new Main();

    int run(int x) { return new Impl().get(x); }
}
