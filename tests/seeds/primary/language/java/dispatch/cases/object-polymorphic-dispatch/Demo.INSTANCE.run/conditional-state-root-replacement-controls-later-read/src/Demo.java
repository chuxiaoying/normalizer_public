import normalizer.intrinsics.N;

class Holder { int v; }

class Demo {
    @N.EntryState
    Holder holder;

    static final Demo INSTANCE = new Demo();

    int run(Holder h, boolean replace) {
        if (replace) holder = h;
        return holder.v;
    }
}
