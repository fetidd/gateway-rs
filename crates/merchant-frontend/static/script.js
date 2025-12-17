document.getElementById('paymentForm').addEventListener('submit', async function(e) {
    e.preventDefault();
    
    const formData = new FormData(this);
    const data = {
        merchant_id: formData.get('merchantId'),
        amount: parseInt(formData.get('amount')),
        currency: formData.get('currency'),
        card_number: formData.get('cardNumber')
    };

    const resultDiv = document.getElementById('result');
    resultDiv.textContent = 'Processing...';
    resultDiv.className = '';

    try {
        // Assuming gateway runs on 8080 and allows CORS or we proxy. 
        // For simplicity, we assume browsers might block this if not on same origin.
        // But since this is a CLI task, I can't easily setup a proxy without more code.
        // I will rely on the user knowing to disable CORS or just testing via curl mostly.
        // OR: I can add CORS headers to the gateway. I should do that.
        
        const response = await fetch('http://localhost:8080/pay', {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json'
            },
            body: JSON.stringify(data)
        });

        const result = await response.json();
        
        if (response.ok) {
            resultDiv.textContent = `Status: ${result.status} (ID: ${result.transaction_id})`;
            if (result.status === 'Approved') {
                resultDiv.className = 'success';
            } else {
                resultDiv.className = 'error';
            }
        } else {
            resultDiv.textContent = `Error: ${result.status}`;
            resultDiv.className = 'error';
        }
    } catch (error) {
        resultDiv.textContent = `Network Error: ${error.message}`;
        resultDiv.className = 'error';
    }
});
