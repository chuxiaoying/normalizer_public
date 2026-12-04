class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean fail) {
        int x = 1;
        int[] values = {4};
        try { x = values[fail ? 1 : 0]; }
        catch (ArrayIndexOutOfBoundsException caught) { return x; }
        return x;
    }
}
