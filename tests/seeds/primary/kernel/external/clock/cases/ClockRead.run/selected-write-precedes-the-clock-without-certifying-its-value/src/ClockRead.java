import normalizer.intrinsics.N;
class Box { int value; }
class ClockRead {
    @N.EntryState Box box;
    long run(boolean persistent) {
        Box target = persistent ? this.box : new Box();
        target.value = 19;
        long sample = N.currentTimeMillis();
        return sample - sample + target.value;
    }
}
class Beans {
    static final ClockRead ENTRY = new ClockRead();
    static { ENTRY.box = new Box(); }
}
