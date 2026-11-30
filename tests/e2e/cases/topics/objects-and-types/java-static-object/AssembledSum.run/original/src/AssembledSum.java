class PortA { int f(int x) { return x; } }
class PortB { int g(int x) { return x; } }

class AssembledSum {
    static final PortA A = new PortA();
    static final PortB B = new PortB();

    static int run(int x) {
        return A.f(x) + B.g(x);
    }
}
