package scheduling;
public final class Calculator {
    private static final int STANDARD_LIMIT = 12;
    private static final int PRIORITY_LIMIT = STANDARD_LIMIT + 7;
    public static int summarize(boolean expedited) {
        return expedited ? PRIORITY_LIMIT : STANDARD_LIMIT;
    }
}
