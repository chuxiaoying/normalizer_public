class SecondFailure extends RuntimeException {}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean fail) {
        int x = 1;
        try {
            if (fail) { x = 2; throw new IllegalArgumentException(); }
            x = 4;
            throw new SecondFailure();
        } catch (IllegalArgumentException caught) { return x + 1; }
        catch (SecondFailure caught) { return x + 2; }
    }
}
