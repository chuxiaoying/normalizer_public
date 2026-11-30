class Helper { int v; }

class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) { return new Helper(x).v; }
}
