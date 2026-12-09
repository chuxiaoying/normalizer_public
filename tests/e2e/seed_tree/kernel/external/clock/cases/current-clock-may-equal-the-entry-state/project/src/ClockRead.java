import normalizer.intrinsics.N;

class ClockRead {
    @N.EntryState long cached;

    boolean run() {
        return N.currentTimeMillis() == cached;
    }
}

class Beans {
    static final ClockRead ENTRY = new ClockRead();
}
