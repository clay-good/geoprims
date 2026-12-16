import html
import re
import sys
import urllib.request

for url in sys.argv[1:]:
    s = urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'})).read().decode('utf8', 'replace')
    s = re.sub(r'<script.*?</script>|<style.*?</style>', '', s, flags=re.S)
    t = html.unescape(re.sub(r'<[^>]+>', ' ', s))
    t = re.sub(r'\s+', ' ', t)
    i = t.find('Log in')
    j = t.find('Book traversal')
    print('####', url)
    print(t[i + 8:j if j > 0 else None][:4000])
