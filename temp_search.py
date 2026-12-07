import urllib.request, json

url = 'https://blog.redlinesoft.net/search.json'
data = json.loads(urllib.request.urlopen(url).read().decode('utf-8'))

query = 'ADK artifact'
query_tokens = [t.lower() for t in query.split()]

results = []
for item in data:
    title = item.get('title', '')
    desc = item.get('description', '')
    tags = item.get('tags', [])
    slug = item.get('slug', '')
    
    score = 0
    title_lower = title.lower()
    desc_lower = desc.lower()
    tags_lower = [t.lower() for t in tags]
    
    if query.lower() in title_lower:
        score += 50
        
    for token in query_tokens:
        if token in title_lower:
            score += 10
        for tag in tags_lower:
            if token == tag:
                score += 8
            elif token in tag:
                score += 4
        if token in desc_lower:
            score += 3
            
    if score > 0:
        results.append((score, item))

results.sort(key=lambda x: x[0], reverse=True)

print(f"Total matching posts: {len(results)}\n")
for score, item in results[:5]:
    print(f"Score: {score}")
    print(f"Title: {item['title']}")
    print(f"Slug: {item['slug']}")
    print(f"Description: {item['description']}")
    print(f"Tags: {item['tags']}")
    print("-" * 50)
