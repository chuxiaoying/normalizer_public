import normalizer.intrinsics.N;

class Partition {
    static int choose(boolean rush, @N.Nullable String memo) {
        if (rush) return 10;
        if (memo != null) return 20;
        return 30;
    }
}
