import normalizer.intrinsics.N;
class Profile {
    int score;
    int getScore() { return score; }
    static long plusUnit(int score) { return (long) score + 1; }
}
class ProfileService {
    @N.External private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }
    long score(int accountId) {
        Profile profile = client.fetch(accountId);
        return Profile.plusUnit(profile.getScore());
    }
}
class ProfileClient {
    native Profile fetch(int accountId);
}
class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
