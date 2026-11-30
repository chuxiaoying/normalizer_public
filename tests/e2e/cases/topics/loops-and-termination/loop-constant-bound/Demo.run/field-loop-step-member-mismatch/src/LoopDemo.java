import normalizer.intrinsics.N;

class LoopDemo {
    @N.EntryState
    int a;

    @N.EntryState
    int b;

    static final LoopDemo INSTANCE = new LoopDemo();

    int run(int n) {
        int total = 0;
        for (this.a = 0; this.a < 10; this.b = this.b + 1) {
            total = total + 1;
        }
        return total;
    }
}
