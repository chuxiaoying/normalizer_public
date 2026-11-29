import normalizer.intrinsics.N;
record Line(long amount) {
    public long amount() { return amount + N.currentTimeMillis(); }
}
class HelloWorld {
    static long addOne(long amount) {
        var line = new Line(amount);
        return line.amount();
    }
}
