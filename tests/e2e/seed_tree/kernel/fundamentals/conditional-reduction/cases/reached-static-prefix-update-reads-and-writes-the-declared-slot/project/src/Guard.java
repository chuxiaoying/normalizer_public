import normalizer.intrinsics.N;

class Guard {
    @N.EntryState static int counter;

    static int allowed() {
        return ++counter;
    }
}
