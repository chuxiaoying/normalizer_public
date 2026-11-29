package services;

public final class Retail extends Base {
    public Retail() {}

    @Override public int quote(boolean bulk) {
        return bulk ? 10 : 7;
    }
}
