
public final class Entry extends Base {
    public Entry() {}
    public int fee(int value) { return value + 1; }
    int quote(int value) { return fee(value); }
    static int run(int value) { return new Entry().quote(value); }
}
