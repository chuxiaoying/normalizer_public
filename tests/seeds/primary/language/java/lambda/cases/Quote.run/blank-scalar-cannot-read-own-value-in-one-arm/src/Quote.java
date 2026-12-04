interface Reader { int get(); }
class Quote {
    static int run(int threshold) {
        int offset;
        if (threshold > 0) { offset = offset + 1; }
        else { offset = 3; }
        Reader reader = () -> offset;
        return reader.get();
    }
}
