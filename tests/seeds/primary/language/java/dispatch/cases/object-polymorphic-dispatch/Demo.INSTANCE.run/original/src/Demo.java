interface Base { default int get(int x) { return x; } }

class Impl implements Base {
    public int get(int x) { return Base.super.get(x); }
}

class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) { return new Impl().get(x); }
}
