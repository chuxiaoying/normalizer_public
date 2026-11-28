import normalizer.intrinsics.N;
interface Reader { int get(); }
class Quote {
    static int run(int threshold) {
        int offset;
        if (N.currentTimeMillis() > threshold) { offset = 2; }
        else { offset = 3; }
        Reader reader = () -> offset;
        return reader.get();
    }
}
