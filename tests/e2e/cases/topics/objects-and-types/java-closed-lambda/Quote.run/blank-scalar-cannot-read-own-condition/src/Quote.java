interface Reader { int get(); }
class Quote {
    static int run(int threshold) {
        int offset;
        if (offset > 0) { offset = 2; }
        else { offset = 3; }
        Reader reader = () -> offset;
        return reader.get();
    }
}
