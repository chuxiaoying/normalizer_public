interface Empty {}

class ImplE implements Empty {
    int f(int x) { return x; }
}

class MainE {
    static int run(int x) {
        ImplE e = new ImplE();
        return e.f(x);
    }
}
