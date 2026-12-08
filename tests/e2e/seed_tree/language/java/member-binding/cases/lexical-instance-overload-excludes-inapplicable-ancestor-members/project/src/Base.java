public class Base {
    public Base() {}
    public int fee(long value) { return 20; }
    public int fee(int value, int extra) { return 30; }
    private int fee(byte value) { return 40; }
    int fee(short value) { return 50; }
    public static int unrelated(int value) { return 60; }
}
