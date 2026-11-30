import normalizer.intrinsics.N;

class LoopDemo {
    @N.EntryState
    int a;

    static final LoopDemo INSTANCE = new LoopDemo();

    int run(int n) {
        int total = 0;
        for (this.a = 0; 10 != this.a; this.a = this.a + 1) {
            total = total + 1;
        }
        return total;
    }
}
