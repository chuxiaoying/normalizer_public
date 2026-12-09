import normalizer.intrinsics.N;

class Matrix {
    static int columns() {
        N.currentTimeMillis();
        throw new IllegalStateException();
    }

    static int unusedDepth() {
        N.currentTimeMillis();
        return 5;
    }

    static int size() {
        return new int[-1][columns()][unusedDepth()].length;
    }
}
