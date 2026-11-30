interface Port { Object get(int x); }

class Impl implements Port {
    public Object get(int x) { return x; }
}

class Calc {
    int compute(Port p, int x) { return p.get(x) == null ? 0 : 1; }
}

class Service {
    static final Service INSTANCE = new Service();

    int run(int x) {
        Calc c = new Calc();
        return c.compute(new Impl(), x);
    }
}
