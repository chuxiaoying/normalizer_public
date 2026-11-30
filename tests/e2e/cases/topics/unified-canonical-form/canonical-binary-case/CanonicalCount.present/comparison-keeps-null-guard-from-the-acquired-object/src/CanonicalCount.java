import normalizer.intrinsics.N;

class Gate {
    int code;
}

class CanonicalCount {
    static boolean present(@N.Nullable Gate gate, int limit) {
        int marker = gate == null ? 10 : 20;
        return marker < limit;
    }
}
