public final class Batch {
    public static int firstId(boolean consolidated) {
        final Integer copies = consolidated ? 1 : 3;
        return new int[copies].length;
    }
}
