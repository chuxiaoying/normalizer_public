class Other { int get(int x) { return x; } }

class Impl {
    public int get(int x) { return Other.super.get(x); }
}

class Demo {
    static final Demo INSTANCE = new Demo();

    int run(int x) { return new Impl().get(x); }
}
