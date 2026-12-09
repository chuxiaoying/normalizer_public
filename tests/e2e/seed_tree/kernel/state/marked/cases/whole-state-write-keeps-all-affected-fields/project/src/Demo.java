import normalizer.intrinsics.N;

class Holder { int v; int revision; }

class Demo {
    @N.EntryState
    Holder holder;

    static final Demo INSTANCE = new Demo();

    int run(Holder h) {
        holder = h;
        return holder.v;
    }
}
